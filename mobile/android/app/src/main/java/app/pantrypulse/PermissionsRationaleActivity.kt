package app.pantrypulse

import android.os.Bundle
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.activity.enableEdgeToEdge
import androidx.appcompat.app.AppCompatActivity

/** Explains what health data PantryPulse reads. Opened by Health Connect's permission screens. */
class PermissionsRationaleActivity : AppCompatActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        val padding = (24 * resources.displayMetrics.density).toInt()
        val content = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(padding, padding, padding, padding)
            addView(TextView(context).apply {
                setText(R.string.rationale_title)
                setTextAppearance(com.google.android.material.R.style.TextAppearance_Material3_HeadlineSmall)
            })
            addView(TextView(context).apply {
                setText(R.string.rationale_body)
                setTextAppearance(com.google.android.material.R.style.TextAppearance_Material3_BodyLarge)
                setPadding(0, padding / 2, 0, 0)
            })
        }
        val root = ScrollView(this).apply { addView(content) }
        setContentView(root)
        applySystemBarPadding(root)
    }
}
