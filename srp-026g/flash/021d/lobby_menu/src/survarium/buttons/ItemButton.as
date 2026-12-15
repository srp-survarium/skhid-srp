package survarium.buttons
{
   import flash.display.MovieClip;
   import flash.display.Sprite;
   import scaleform.clik.constants.InvalidationType;
   import scaleform.clik.controls.Button;
   import survarium.core.Icon;
   
   public class ItemButton extends Button
   {
      
      public var icon:MovieClip;
      
      public var contentCanvas:Sprite;
      
      public function ItemButton()
      {
         super();
      }
      
      override protected function configUI() : void
      {
         super.configUI();
         preventAutosizing = true;
         constraintsDisabled = true;
      }
      
      override public function set data(param1:Object) : void
      {
         _data = param1;
         this.updateContent();
         invalidateData();
      }
      
      protected function updateContent() : void
      {
         var _loc1_:Icon = null;
         var _loc2_:Number = NaN;
         if(_data)
         {
            textField.text = String(_data.name);
            if(Boolean(_data.icon) && _data.icon is Icon)
            {
               if(this.contentCanvas.numChildren)
               {
                  this.contentCanvas.removeChildAt(0);
               }
               _loc1_ = _data.icon;
               _loc2_ = Math.min(_width / _loc1_.width,_height / _loc1_.height,1);
               this.contentCanvas.scaleX = _loc2_ / scaleX;
               this.contentCanvas.scaleY = _loc2_ / scaleY;
               this.contentCanvas.y = -10;
               this.contentCanvas.x = 4;
               this.contentCanvas.addChild(_data.icon);
            }
         }
         else
         {
            textField.text = "";
            if(this.contentCanvas.numChildren)
            {
               this.contentCanvas.removeChildAt(0);
            }
         }
      }
      
      override protected function draw() : void
      {
         super.draw();
         if(isInvalid(InvalidationType.DATA))
         {
            this.updateContent();
         }
      }
   }
}

