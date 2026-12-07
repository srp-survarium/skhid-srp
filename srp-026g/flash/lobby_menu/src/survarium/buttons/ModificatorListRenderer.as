package survarium.buttons
{
   import flash.display.Sprite;
   import flash.geom.ColorTransform;
   import flash.text.StyleSheet;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import scaleform.clik.controls.ListItemRenderer;
   
   public class ModificatorListRenderer extends ListItemRenderer
   {
      
      public var iconContainer:Sprite;
      
      public var textFieldLabel:TextField;
      
      // The original movie places the game's reroll lock (one modification an item) on the reroll
      // window's rows (SrvModifierLabeledRendererSlectable); it is not used (configUI hides it).
      public var lockIcon:Sprite;
      
      protected var _content:Sprite = null;

      private var labelWidth:Number;
      private var labelScaleX:Number;
      private var labelScaleY:Number;
      
      public function ModificatorListRenderer()
      {
         super();
         this.textFieldLabel.styleSheet = styles();
      }
      
      // The rows' styles: a line's text white, its value green a gain, red a loss, gold the best
      // roll (ModificationRolls.style); a new sheet each call, one a row.
      public static function styles() : StyleSheet
      {
         var styleSheet:StyleSheet = new StyleSheet();
         styleSheet.setStyle("current",{color:"#b3ea97"});
         styleSheet.setStyle("yellow",{color:"#D79342"});
         styleSheet.setStyle("gray",{color:"#5b6261"});
         styleSheet.setStyle("small",{color:"#5b6261",size:2,fontSize:2});
         styleSheet.setStyle("green",{color:"#87A816"});
         styleSheet.setStyle("gold",{color:"#e9b838"});
         styleSheet.setStyle("red",{color:"#960F0E"});
         styleSheet.setStyle("white",{color:"#BCCBCB"});
         return styleSheet;
      }
      
      // A style's colour (#rrggbb) in the rows' sheet.
      public static function colour(style:String) : String
      {
         return styles().getStyle(style).color;
      }
      
      protected function set content(value:Sprite) : void
      {
         trace("content",this._content === value);
         if(this._content === value)
         {
            return;
         }
         if(this._content)
         {
            if(this.iconContainer.contains(this._content))
            {
               this.iconContainer.removeChild(this._content);
            }
         }
         _content = value;
         if(this._content == null)
         {
            return;
         }
         if(this._content != this)
         {
            this.iconContainer.addChild(this._content);
         }
      }
      
      override public function set data(value:Object) : void
      {
         super.data = value;
         invalidateData();
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         preventAutosizing = true;
         labelWidth = textFieldLabel.width;
         labelScaleX = textFieldLabel.scaleX;
         labelScaleY = textFieldLabel.scaleY;
         textFieldLabel.wordWrap = false;
         textFieldLabel.autoSize = TextFieldAutoSize.LEFT;
         if(this.lockIcon)
         {
            this.lockIcon.visible = false;
         }
      }
      
      override protected function updateText() : void
      {
         super.updateText();
         if(_data)
         {
            trace("updateMLR::",_data.label,_data.state);
            // A row can be reused for another bonus. Measure at its authored scale each time.
            textFieldLabel.scaleX = labelScaleX;
            textFieldLabel.text = _data.label;
            // Standalone rows in the weight and speed tooltips size their panel to their text.
            var fit:Number = owner == null ? 1 : Math.min(1,labelWidth / textFieldLabel.width);
            textFieldLabel.scaleX = labelScaleX * fit;
            textFieldLabel.scaleY = labelScaleY * fit;
            content = _data.icon;
            // The reroll window's bonuses show their range on hover: `name` is the tip's text
            // (ModificationRolls.withRange: the reroll window, the craft window's new bonus).
            _tooltipRenderer = _data.rollRange ? SrvProfileTipRendererStyled : null;
            this.iconContainer.transform.colorTransform = new ColorTransform();
         }
      }
   }
}

