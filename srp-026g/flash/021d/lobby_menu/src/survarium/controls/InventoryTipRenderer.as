package survarium.controls
{
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import scaleform.clik.controls.TipRenderer;
   
   public class InventoryTipRenderer extends TipRenderer
   {
      
      public var textField:TextField;
      
      public var descrField:TextField;
      
      public var background:Sprite;
      
      public var spriteAnchor:Sprite;
      
      public var _propsGrid:PropsGrid;
      
      public var item_back:MovieClip;
      
      protected var _height:Number;
      
      protected var _width:Number;
      
      public function InventoryTipRenderer()
      {
         super();
         this._height = height;
         this._width = width;
      }
      
      override protected function invalidateData() : void
      {
         if(!_data)
         {
            return;
         }
         if(this.textField)
         {
            this.textField.text = _data.name;
         }
         if(_data.properties is Array)
         {
            this._propsGrid.combineDescription(_data.properties);
         }
         else
         {
            this._propsGrid.combineDescription(new Array());
         }
         if(_data.item_description != undefined)
         {
            this.descrField.wordWrap = true;
            this.descrField.multiline = true;
            this.descrField.autoSize = TextFieldAutoSize.LEFT;
            this.descrField.text = _data.item_description;
         }
         else
         {
            _data.item_description = "";
            this.descrField.text = "";
            removeChild(this.descrField);
         }
         this._propsGrid.y = this.descrField.y + this.descrField.textHeight + 5;
         this.background.height = this._propsGrid.y + this._propsGrid.getBounds(this).height + 20;
         trace("setBackGround",this.background.height,this._propsGrid.getBounds(this).height,this._propsGrid.y);
      }
   }
}

