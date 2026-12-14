package survarium.controls
{
   import flash.display.Sprite;
   import survarium.Util;
   
   public class LabelDiffIndicatorValues extends LabelDiffIndicator
   {
      
      public function LabelDiffIndicatorValues()
      {
         super();
      }
      
      override public function set value(param1:Number) : void
      {
         var _loc2_:Number = Math.max(_minimum,param1);
         if(_value == _loc2_)
         {
            return;
         }
         _value = _loc2_;
         this.updatePosition();
      }
      
      override protected function updatePosition() : void
      {
         var _loc1_:Number = NaN;
         var _loc3_:String = null;
         var _loc4_:Sprite = null;
         if(!enabled)
         {
            return;
         }
         _valueDiff = _otherValue - _value;
         var _loc2_:Number = Math.max(maximum,value);
         if(_valueDiff > 0)
         {
            _loc1_ = (_value - _minimum) / (_loc2_ - _minimum);
         }
         else
         {
            _loc1_ = (_value - _minimum + _valueDiff) / (_loc2_ - _minimum);
         }
         _loc1_ = Math.min(_loc1_,1);
         mc_value.width = _size * _loc1_;
         if(_valueDiff == 0)
         {
            mc_diff_positive.width = 0;
            mc_diff_negative.width = 0;
         }
         else
         {
            if(!_direction)
            {
               if(_valueDiff > 0)
               {
                  mc_diff_negative.width = 0;
                  _loc4_ = mc_diff_positive;
               }
               else
               {
                  mc_diff_positive.width = 0;
                  _loc4_ = mc_diff_negative;
               }
            }
            else if(_valueDiff > 0)
            {
               mc_diff_positive.width = 0;
               _loc4_ = mc_diff_negative;
            }
            else
            {
               mc_diff_negative.width = 0;
               _loc4_ = mc_diff_positive;
            }
            _loc4_.x = mc_value.width + 1 + mc_value.x;
            _loc1_ = Math.abs(_valueDiff - _minimum) / (_loc2_ - _minimum);
            _loc4_.width = (_size - 1) * _loc1_;
         }
         if(_label)
         {
            textFieldLabel.text = _label;
         }
         if(_valueDiff == 0)
         {
            _loc3_ = "";
         }
         else
         {
            _loc3_ = (_valueDiff > 0 ? "+" : "") + Util.getNumberString(_valueDiff).toString();
         }
         if(_valueDiff == 0)
         {
            textFieldValue.textColor = 13356477;
            textFieldValue.text = _prefix + Util.getNumberString(value) + "/" + Util.getNumberString(maximum) + _postfix;
         }
         else
         {
            if(_direction == 1)
            {
               textFieldValue.textColor = _valueDiff < 0 ? 10208199 : 15312800;
            }
            else
            {
               textFieldValue.textColor = _valueDiff < 0 ? 15312800 : 10208199;
            }
            textFieldValue.text = _prefix + Util.getNumberString(value) + "/" + Util.getNumberString(maximum) + _postfix;
         }
      }
   }
}

